Add-Type -AssemblyName System.Drawing
# Native vector paths in a 256 x 256 design grid. Rasterize the new mark at 4x.
$canvas=[Drawing.Bitmap]::new(1024,1024)
$draw=[Drawing.Graphics]::FromImage($canvas)
$draw.SmoothingMode=[Drawing.Drawing2D.SmoothingMode]::AntiAlias
$draw.ScaleTransform(4,4)
$tile=[Drawing.Drawing2D.GraphicsPath]::new()
$tile.AddArc(4,4,100,100,180,90);$tile.AddArc(152,4,100,100,270,90)
$tile.AddArc(152,152,100,100,0,90);$tile.AddArc(4,152,100,100,90,90);$tile.CloseFigure()
$ink=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(15,15,15))
$gold=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(230,185,122))
$line=[Drawing.Pen]::new([Drawing.Color]::FromArgb(79,65,47),3)
$draw.FillPath($ink,$tile);$draw.DrawPath($line,$tile)
$arrow=[Drawing.Pen]::new($gold,30)
$arrow.StartCap=$arrow.EndCap=[Drawing.Drawing2D.LineCap]::Round
$arrow.LineJoin=[Drawing.Drawing2D.LineJoin]::Round
$draw.DrawLine($arrow,126,48,126,150)
$draw.DrawLines($arrow,[Drawing.Point[]]@([Drawing.Point]::new(65,96),[Drawing.Point]::new(126,156),[Drawing.Point]::new(187,96)))
$arrow.Width=19
$draw.DrawLine($arrow,45,203,136,203)
$font=[Drawing.Font]::new('Segoe UI',52,[Drawing.FontStyle]::Bold,[Drawing.GraphicsUnit]::Pixel)
$draw.DrawString('Su',$font,$gold,153,167)
$canvas.Save("$pwd\assets\Su.png",[Drawing.Imaging.ImageFormat]::Png)
foreach($o in @($font,$arrow,$line,$ink,$gold,$tile,$draw,$canvas)){$o.Dispose()}
$src=[Drawing.Image]::FromFile("$pwd\assets\Su.png")
$sizes=16,24,32,48,64,128,256
$ico=[IO.BinaryWriter]::new([IO.File]::Create("$pwd\assets\Su.ico"))
$ico.Write([uint16]0);$ico.Write([uint16]1);$ico.Write([uint16]$sizes.Count)
$offset=6+16*$sizes.Count
$data=@()
foreach($s in $sizes) {
 $image=[Drawing.Bitmap]::new($s,$s)
 $g=[Drawing.Graphics]::FromImage($image)
 $g.InterpolationMode=[Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
 $g.PixelOffsetMode=[Drawing.Drawing2D.PixelOffsetMode]::HighQuality
 $g.DrawImage($src,0,0,$s,$s)
 $ms=[IO.MemoryStream]::new()
 $image.Save($ms,[Drawing.Imaging.ImageFormat]::Png)
 $data+=,($ms.ToArray())
 if($s -in 16,32,48,128){[IO.File]::WriteAllBytes("$pwd\extension\su$s.png",$ms.ToArray())}
 if($s -eq 64){
 $rgba=[IO.BinaryWriter]::new([IO.File]::Create("$pwd\assets\su.rgba"))
 for($y=0;$y -lt $s;$y++){for($x=0;$x -lt $s;$x++){$px=$image.GetPixel($x,$y);$rgba.Write([byte[]]@($px.R,$px.G,$px.B,$px.A))}}
 $rgba.Dispose()
 }
 $ico.Write([byte[]]@(($s%256),($s%256),0,0,1,0,32,0));$ico.Write([int]$ms.Length);$ico.Write([int]$offset);$offset+=$ms.Length
 $ms.Dispose();$g.Dispose();$image.Dispose()
}
foreach($b in $data){$ico.Write([byte[]]$b)}
$ico.Dispose();$src.Dispose()

