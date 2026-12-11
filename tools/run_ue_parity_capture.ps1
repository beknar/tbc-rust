# Run a deterministic UE5 parity capture on random_dungeonmagic_level5 in the running Unreal Editor.
# Usage: .\tools\run_ue_parity_capture.ps1 [-SessionSeed 13422] [-OutPath fixtures\ue5-parity-baseline.json] [-Tag gate3]
param(
    [int]$SessionSeed = 13422,
    [string]$Hero = "Warrior",
    [string]$OutPath = "E:\code\tbc-rust\tbc-rust\fixtures\ue5-parity-baseline.json",
    [string]$Tag = "gate3",
    [int]$MaxSeconds = 300
)

$py = $env:UE_PY; if (-not $py) { $py = "python" }
$ex = "E:\code\tbc-rust\claude-ue5\pipeline\blender_numpy\ue_exec.py"
$log = "E:\code\claude-ue5\claude_ue5\Saved\Logs\claude_ue5.log"
$capture = Join-Path $PSScriptRoot "capture_ue_parity.py"
$level = "random_dungeonmagic_level5"

$prep = @"
import unreal
les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
if w is None or w.get_name() != '$level':
    les.load_level('/Game/RandomDungeon/Maps/$level')
    w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
gen = unreal.GameplayStatics.get_all_actors_of_class(w, unreal.RDDungeonGenerator)[0]
orig_seed = int(gen.get_editor_property('fixed_session_seed'))
orig_hero = str(gen.get_editor_property('default_hero'))
gen.set_editor_property('fixed_session_seed', $SessionSeed)
gen.set_editor_property('default_hero', '$Hero')
unreal.SystemLibrary.execute_console_command(None, 'rd.HeroMenu 0')
print('PREP_OK', orig_seed, orig_hero)
"@

$restore = @"
import unreal
unreal.SystemLibrary.execute_console_command(None, 'rd.HeroMenu 1')
w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
if w is not None:
    gens = unreal.GameplayStatics.get_all_actors_of_class(w, unreal.RDDungeonGenerator)
    if gens:
        gens[0].set_editor_property('fixed_session_seed', 0)
        gens[0].set_editor_property('default_hero', 'Summoner')
print('RESTORE_OK')
"@

$stop = "import unreal; unreal.get_editor_subsystem(unreal.LevelEditorSubsystem).editor_request_end_play()"
$begin = "import unreal; unreal.get_editor_subsystem(unreal.LevelEditorSubsystem).editor_request_begin_play(); print('pie requested')"
$isup = "import unreal; g = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_game_world(); print('PIE', g.get_path_name() if g else None)"

$prepOut = & $py $ex -c $prep 2>$null
if ("$prepOut" -notmatch "PREP_OK") {
    Write-Error "Prep failed: $prepOut"
    exit 1
}

$pat = "UEPARITY done \| $Tag \|"
$errPat = "UEPARITY error \| $Tag \|"
$n0 = (Select-String -Path $log -Pattern $pat -ErrorAction SilentlyContinue | Measure-Object).Count
$e0 = (Select-String -Path $log -Pattern $errPat -ErrorAction SilentlyContinue | Measure-Object).Count

& $py $ex -c $begin 2>$null | Out-Null
$up = $false
for ($k = 0; $k -lt 36 -and -not $up; $k++) {
    Start-Sleep 5
    $o = & $py $ex -c $isup 2>$null
    if ("$o" -match "UEDPIE_0_$level\.") { $up = $true }
    elseif ($k % 6 -eq 5 -and "$o" -notmatch "UEDPIE") { & $py $ex -c $begin 2>$null | Out-Null }
}
if (-not $up) {
    & $py $ex -c $stop 2>$null | Out-Null
    & $py $ex -c $restore 2>$null | Out-Null
    Write-Error "PIE did not start on $level"
    exit 1
}

Start-Sleep 10
$arm = & $py $ex $capture $OutPath $Tag 2>$null
if ("$arm" -notmatch "ue parity capture armed") {
    & $py $ex -c $stop 2>$null | Out-Null
    & $py $ex -c $restore 2>$null | Out-Null
    Write-Error "Arm failed: $arm"
    exit 1
}

$elapsed = 0
$line = $null
while ($elapsed -lt $MaxSeconds) {
    Start-Sleep 5
    $elapsed += 5
    if (-not (Get-Process UnrealEditor -ErrorAction SilentlyContinue)) {
        Write-Error "UnrealEditor exited unexpectedly"
        exit 1
    }
    $done = Select-String -Path $log -Pattern $pat -ErrorAction SilentlyContinue
    if (($done | Measure-Object).Count -gt $n0) {
        $line = ($done | Select-Object -Last 1).Line
        break
    }
    $err = Select-String -Path $log -Pattern $errPat -ErrorAction SilentlyContinue
    if (($err | Measure-Object).Count -gt $e0) {
        $line = ($err | Select-Object -Last 1).Line
        break
    }
}

Start-Sleep 2
& $py $ex -c $stop 2>$null | Out-Null
Start-Sleep 5
& $py $ex -c $restore 2>$null | Out-Null

if ($line) {
    Write-Output $line.Substring($line.IndexOf("UEPARITY"))
    if ($line -match "UEPARITY error") { exit 1 }
} else {
    Write-Error "Timed out after $MaxSeconds s waiting for UEPARITY result"
    exit 1
}
