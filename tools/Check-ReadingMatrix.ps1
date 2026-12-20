# Windows source and GDI+ checks. Run from the repository with pwsh -File tools/Check-ReadingMatrix.ps1.
param([switch]$NoReport)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot
$model = Get-Content "$root/src/model.rs" -Raw -Encoding UTF8
$main = Get-Content "$root/src/main.rs" -Raw -Encoding UTF8
$view = Get-Content "$root/src/view.rs" -Raw -Encoding UTF8
$shell = Get-Content "$root/src/shell.rs" -Raw -Encoding UTF8
function Get-ReadingMatch($source, $pattern) {
    $match = [regex]::Match($source,$pattern)
    if (!$match.Success) { throw "Review matrix assumptions for $pattern" }
    $match.Groups[1].Value
}
function Get-ReadingValues($field, $control) {
    $initial = [int](Get-ReadingMatch $model "\b$field\s*:\s*(\d+),")
    $bounds = [regex]::Matches($main,"s\.$field\s*=.*?clamp\((\d+),\s*(\d+)\)")
    if ($bounds.Count -ne 2) { throw "Missing bounds for $field" }
    $low = [int]$bounds[0].Groups[1].Value
    $high = [int]$bounds[0].Groups[2].Value
    if ($low -ne [int]$bounds[1].Groups[1].Value -or $high -ne [int]$bounds[1].Groups[2].Value) { throw "Load and UI bounds differ for $field" }
    $step = [int](Get-ReadingMatch $view ('"'+$control+'",\s*format!\([^)]+\),\s*(\d+)'))
    # Clamped endpoints can start a different sequence from the default.
    $seen = [Collections.Generic.HashSet[int]]::new()
    $queue = [Collections.Generic.Queue[int]]::new()
    $queue.Enqueue($initial)
    while ($queue.Count) {
        $n = $queue.Dequeue()
        if ($seen.Add($n)) {
            $queue.Enqueue([Math]::Max($low,$n-$step))
            $queue.Enqueue([Math]::Min($high,$n+$step))
        }
    }
    $seen | Sort-Object
}
function Get-ReadingLight($hex) {
    $channels = foreach ($offset in 2,4,6) {
        $x = [Convert]::ToInt32($hex.Substring($offset,2),16)/255.0
        if ($x -le .04045) { $x/12.92 } else { [Math]::Pow(($x+.055)/1.055,2.4) }
    }
    .05 + .2126*$channels[0] + .7152*$channels[1] + .0722*$channels[2]
}
$sizes = @(Get-ReadingValues size size)
$spacing = @(Get-ReadingValues space line)
$widths = @(Get-ReadingValues width width)
$fonts = [regex]::Matches((Get-ReadingMatch $model 'FONTS:.*?=\s*\[([^\]]+)\]'),'"([^"]+)"')
$modes = [int](Get-ReadingMatch $main 's\.mode %= (\d+)')
$themes = [regex]::Matches($model,'"([\w ]+)",\s*((?:0x[\da-f]{6},\s*){6})')
$tints = [regex]::Matches((Get-ReadingMatch $view 'const TINT:.*?=\s*\[([^\]]+)\]'),'0x[\da-f]{6}')
if ($themes.Count -ne 13 -or $tints.Count -ne $themes.Count -or $fonts.Count -ne 6 -or $modes -ne 4) { throw 'Update theme, font or mode coverage' }
$report = @('Windows reader source and GDI+ metrics. No rendered screenshots are counted.')
$android = Get-Content "$root/Android/src/Palette.java" -Raw -Encoding UTF8
$mobile = [regex]::Matches($android,'new Palette\("([^"]+)",([^)]*)\)')
if ($mobile.Count -ne $themes.Count) { throw 'Android and Windows have different theme counts' }
$issues = @()
for ($i=0;$i -lt $themes.Count;$i++) {
    $theme = $themes[$i].Groups[1].Value
    $desktopColors = ($themes[$i].Groups[2].Value -replace '\s','') + $tints[$i].Value
    $mobileColors = $mobile[$i].Groups[2].Value -replace '\s','' -replace '0xff([\da-f]{6})','0x$1'
    if ($theme -cne $mobile[$i].Groups[1].Value -or $desktopColors -ne $mobileColors) {
        throw "Android and Windows disagree on $theme"
    }
    $light = @(foreach ($color in [regex]::Matches($themes[$i].Groups[2].Value,'0x[\da-f]{6}')) { Get-ReadingLight $color.Value })
    $light += Get-ReadingLight $tints[$i].Value
    $minimum = 100
    foreach ($fg in 2,3,4) {
        foreach ($bg in 0,1,5,6) {
            $ratio = [Math]::Max($light[$fg],$light[$bg])/[Math]::Min($light[$fg],$light[$bg])
            if ($ratio -lt $minimum) { $minimum = $ratio }
            if ($ratio -lt 4.5) { $issues += "$theme foreground $fg on background $bg below 4.5" }
        }
    }
    $report += "$theme minimum text contrast {0:F2} across ink, muted and accent on background, surface, soft and tint." -f $minimum
}
# Rune uses logical points. Check the real shell padding against the space
# reserved in panel_geometry so a change on only one side cannot pass silently.
$geometry = Get-ReadingMatch $view '(?s)fn panel_geometry\b[^{]*\{(.*?)\r?\n\}'
$insets = [regex]::Match($geometry,'let\s+inset\s*=\s*if\s+viewport\s*<\s*(\d+)\.0*\s*\{\s*(\d+)\.0*\s*\}\s*else\s*\{\s*(\d+)\.0*\s*\}')
if (!$insets.Success) { throw 'Review the compact and regular inset rules in panel_geometry' }
$threshold = [int]$insets.Groups[1].Value
$small = [int]$insets.Groups[2].Value
$large = [int]$insets.Groups[3].Value
$margin = [int](Get-ReadingMatch $geometry 'width\.min\(\s*viewport\s*-\s*(\d+)\.0*\s*-\s*inset\s*-\s*inset\s*\)')
$padding = [int](Get-ReadingMatch $shell 'let\s+mut\s+center\s*=[^;]*?\.padding\((\d+)\.0*\)')
if ($margin -ne 2*$padding) { throw 'Reader shell padding and panel width allowance disagree' }
$minimumWindow = [int](Get-ReadingMatch $main '\bmin_size:\s*Some\(\s*\(\s*(\d+)\.')
$initialWindow = [int](Get-ReadingMatch $main 'AppSpec::new\(\s*"FolioQuest",\s*\(\s*(\d+)\.')
$windows = @($minimumWindow,($threshold-1),$threshold,$initialWindow,1440) | Sort-Object -Unique
$columns = foreach ($window in $windows) {
    $pad = if ($window -lt $threshold) {$small} else {$large}
    foreach ($width in $widths) {
        $column = [Math]::Min($width,($window-$margin-2*$pad))
        if ($column -le 0 -or $column+2*$pad+$margin -gt $window) { throw "Card outside $window" }
        $column
    }
}
$bitmap = [Drawing.Bitmap]::new(1,1)
$graphics = [Drawing.Graphics]::FromImage($bitmap)
$graphics.PageUnit = [Drawing.GraphicsUnit]::Pixel
$format = [Drawing.StringFormat]::GenericTypographic
$cases = 0
$privateFonts = [Drawing.Text.PrivateFontCollection]::new()
try {
    $privateFonts.AddFontFile((Resolve-Path "$root/assets/google-sans.ttf").Path)
    $google = $privateFonts.Families | Where-Object Name -eq 'Google Sans' | Select-Object -First 1
    if (!$google) { throw 'Bundled Google Sans unavailable' }
    foreach ($family in $fonts) {
        $name = $family.Groups[1].Value
        $worst = 0.0
        foreach ($size in $sizes) {
            $face = if ($name -eq 'Google Sans') { $google } else { $name }
            $font = [Drawing.Font]::new($face,$size,[Drawing.FontStyle]::Regular,[Drawing.GraphicsUnit]::Pixel)
            try {
                if ($font.Name -ne $name) { throw "Missing font $name" }
                $height = $font.GetHeight(96)
                $worst = [Math]::Max($worst,($height/$size))
                $word = $graphics.MeasureString('characteristics',$font,9999,$format).Width
                foreach ($column in $columns) {
                    if ($word -gt $column) { throw "$name $size sample word exceeds $column px" }
                }
                foreach ($line in $spacing) {
                    if ($size*$line/10 -lt $height) { $issues += "$name $size px spacing $line/10 below native line box" }
                    # Color and mode do not change the passage font, spacing or column.
                    $cases += $columns.Count*$themes.Count*$modes
                }
            } finally { $font.Dispose() }
        }
        $report += "$name native line box {0:F3} em" -f $worst
    }
} finally { $privateFonts.Dispose(); $format.Dispose(); $graphics.Dispose(); $bitmap.Dispose() }
$report += "$cases factored combinations across $($themes.Count) themes, $($fonts.Count) fonts, $modes modes, $($sizes.Count) sizes, $($spacing.Count) spacings, $($widths.Count) widths and viewports $windows logical points."
$report += 'Checked card bounds, sample word fit and nominal line box. Long tokens, scroll behavior and GPU rendering require separate checks.'
$report += "$($issues.Count) warnings or failures."
$report += $issues | Select-Object -First 10
if (!$NoReport) {
    New-Item -ItemType Directory -Force "$root/target" | Out-Null
    $report | Set-Content "$root/target/reading-matrix.txt" -Encoding UTF8
}
$report
if ($issues.Count) { throw 'Reader matrix checks failed. Review the warnings above.' }
