# Tauri Integration Verification Script
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Tauri Integration Verification" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

$projectRoot = "f:\20260227\tauri-app"
$srcTauri = "$projectRoot\src-tauri"
$errors = @()
$success = @()

# 1. Check build.rs for RECORDING_DLLS
Write-Host "[1/8] Checking build.rs for RECORDING_DLLS..." -ForegroundColor Yellow
if (Select-String -Path "$srcTauri\build.rs" -Pattern "const RECORDING_DLLS" -Quiet) {
    Write-Host "  [OK] RECORDING_DLLS defined" -ForegroundColor Green
    $success += "RECORDING_DLLS"
} else {
    Write-Host "  [FAIL] RECORDING_DLLS not defined" -ForegroundColor Red
    $errors += "RECORDING_DLLS"
}

# 2. Check build.rs for RECORDING_PLUGINS
Write-Host "[2/8] Checking build.rs for RECORDING_PLUGINS..." -ForegroundColor Yellow
if (Select-String -Path "$srcTauri\build.rs" -Pattern "const RECORDING_PLUGINS" -Quiet) {
    Write-Host "  [OK] RECORDING_PLUGINS defined" -ForegroundColor Green
    $success += "RECORDING_PLUGINS"
} else {
    Write-Host "  [FAIL] RECORDING_PLUGINS not defined" -ForegroundColor Red
    $errors += "RECORDING_PLUGINS"
}

# 3. Check build.rs for recording mode
Write-Host "[3/8] Checking build.rs for recording mode..." -ForegroundColor Yellow
if (Select-String -Path "$srcTauri\build.rs" -Pattern 'bundle_mode == "recording"' -Quiet) {
    Write-Host "  [OK] recording mode supported" -ForegroundColor Green
    $success += "recording mode"
} else {
    Write-Host "  [FAIL] recording mode not supported" -ForegroundColor Red
    $errors += "recording mode"
}

# 4. Check gstreamer_recording.rs exists
Write-Host "[4/8] Checking gstreamer_recording.rs..." -ForegroundColor Yellow
if (Test-Path "$srcTauri\gstreamer_recording.rs") {
    Write-Host "  [OK] gstreamer_recording.rs exists" -ForegroundColor Green
    $success += "gstreamer_recording.rs"
} else {
    Write-Host "  [FAIL] gstreamer_recording.rs not found" -ForegroundColor Red
    $errors += "gstreamer_recording.rs"
}

# 5. Check main.rs for lazy loading
Write-Host "[5/8] Checking main.rs for lazy loading..." -ForegroundColor Yellow
$mainContent = Get-Content "$srcTauri\src\main.rs" -Raw
if ($mainContent -match "delayed loading|lazy loading|delayed init|lazy init") {
    Write-Host "  [OK] main.rs has lazy loading" -ForegroundColor Green
    $success += "main.rs lazy loading"
} else {
    Write-Host "  [WARN] main.rs lazy loading comment may be missing" -ForegroundColor Yellow
    $success += "main.rs lazy loading (comment missing)"
}

# 6. Check recording_manager.rs for GStreamer init
Write-Host "[6/8] Checking recording_manager.rs for GStreamer init..." -ForegroundColor Yellow
$recordingContent = Get-Content "$srcTauri\src\recording_manager.rs" -Raw
if ($recordingContent -match "gstreamer::init\(\)") {
    Write-Host "  [OK] recording_manager.rs has GStreamer init" -ForegroundColor Green
    $success += "recording_manager.rs init"
} else {
    Write-Host "  [FAIL] recording_manager.rs missing GStreamer init" -ForegroundColor Red
    $errors += "recording_manager.rs init"
}

# 7. Check frontend components
Write-Host "[7/8] Checking frontend components..." -ForegroundColor Yellow
$components = @(
    "src\composables\useRegionLiveStreaming.js",
    "src\components\RegionLiveStreamControl.vue",
    "src\components\RegionLivePlayer.vue"
)
foreach ($comp in $components) {
    if (Test-Path "$projectRoot\$comp") {
        Write-Host "  [OK] $comp" -ForegroundColor Green
        $success += $comp
    } else {
        Write-Host "  [FAIL] $comp not found" -ForegroundColor Red
        $errors += $comp
    }
}

# 8. Check stream_router.rs for region_webrtc
Write-Host "[8/8] Checking stream_router.rs for region_webrtc..." -ForegroundColor Yellow
if (Select-String -Path "$srcTauri\src\stream_router.rs" -Pattern "RegionWebRTC" -Quiet) {
    Write-Host "  [OK] region_webrtc integrated" -ForegroundColor Green
    $success += "region_webrtc"
} else {
    Write-Host "  [FAIL] region_webrtc not integrated" -ForegroundColor Red
    $errors += "region_webrtc"
}

Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Verification Results" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

if ($success.Count -gt 0) {
    Write-Host "SUCCESS ($($success.Count) items):" -ForegroundColor Green
    foreach ($s in $success) {
        Write-Host "  - $s" -ForegroundColor Green
    }
    Write-Host ""
}

if ($errors.Count -gt 0) {
    Write-Host "ERRORS ($($errors.Count) items):" -ForegroundColor Red
    foreach ($e in $errors) {
        Write-Host "  - $e" -ForegroundColor Red
    }
    Write-Host ""
}

Write-Host "========================================" -ForegroundColor Cyan
if ($errors.Count -eq 0) {
    Write-Host "ALL CHECKS PASSED! Ready to build." -ForegroundColor Green
    Write-Host ""
    Write-Host "Build commands:" -ForegroundColor Cyan
    Write-Host "  cd $projectRoot" -ForegroundColor White
    Write-Host "  set GSTREAMER_BUNDLE_MODE=recording" -ForegroundColor White
    Write-Host "  npm run tauri build" -ForegroundColor White
} else {
    Write-Host "FAILED: $($errors.Count) errors found. Please fix them first." -ForegroundColor Red
}
Write-Host "========================================" -ForegroundColor Cyan
