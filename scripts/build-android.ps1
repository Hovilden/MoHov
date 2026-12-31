# Compila la app Android (APK release firmado con la clave de depuración) y la copia
# a src-tauri/resources (para incrustarla en el instalador) y a instalador/.
# Requisitos: JDK 17+ y Android SDK con la plataforma 37 y build-tools.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$android = Join-Path $root 'android'

if (-not $env:ANDROID_HOME) {
  $candidate = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
  if (Test-Path $candidate) { $env:ANDROID_HOME = $candidate; $env:ANDROID_SDK_ROOT = $candidate }
}
if (-not $env:JAVA_HOME) {
  $jbr = 'C:\Program Files\Android\Android Studio\jbr'
  if (Test-Path (Join-Path $jbr 'bin\java.exe')) { $env:JAVA_HOME = $jbr }
}

$gradle = (Get-Command gradle.bat -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (-not $gradle) {
  $candidates = @(
    (Join-Path $env:USERPROFILE 'dev\tools\gradle-9.9.3\bin\gradle.bat'),
    (Join-Path $PSScriptRoot 'gradle\bin\gradle.bat')
  )
  $gradle = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $gradle) {
  $wrapper = Join-Path $android 'gradlew.bat'
  if (Test-Path $wrapper) { $gradle = $wrapper } else { throw 'No se encontró Gradle (gradle.bat o android\gradlew.bat).' }
}

Push-Location $android
try {
  & $gradle --no-daemon assembleRelease
  if ($LASTEXITCODE -ne 0) { throw "Gradle falló con código $LASTEXITCODE" }
} finally {
  Pop-Location
}

$apk = Join-Path $android 'app\build\outputs\apk\release\app-release.apk'
if (-not (Test-Path $apk)) { throw "No se generó el APK: $apk" }
$res = Join-Path $root 'src-tauri\resources'
$inst = Join-Path $root 'instalador'
New-Item -ItemType Directory -Force -Path $res, $inst | Out-Null
Copy-Item $apk (Join-Path $res 'MoHov-android.apk') -Force
Copy-Item $apk (Join-Path $inst 'MoHov-android.apk') -Force
$size = (Get-Item $apk).Length
Write-Output "APK listo: $apk ($size bytes) -> src-tauri\resources\MoHov-android.apk y instalador\MoHov-android.apk"
