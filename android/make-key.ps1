# Makes the key that signs the Android app, once. Android only accepts an update that is
# signed with the same key, so keep the file safe and never put it in the project folder.
#
# Run it from the project folder:
#   powershell -ExecutionPolicy Bypass -File android\make-key.ps1
#
# It uses the openssl that comes with Git for Windows.

$folder = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "MoBe keys"
$file = Join-Path $folder "capsize-android.p12"
$note = Join-Path $folder "capsize-android-secret.txt"

if (Test-Path $file) {
    Write-Host "There is already a key: $file"
    if (Test-Path $note) {
        Get-Content $note -Raw | ForEach-Object { $_.Trim() } | Set-Clipboard
        Write-Host "Its secret for GitHub is on the clipboard again."
    }
    exit
}

# git.exe is in Git\cmd, Git\bin or Git\mingw64\bin.
$git = (Get-Command git -ErrorAction SilentlyContinue).Source
$openssl = $null
$dir = if ($git) { Split-Path $git } else { $null }
while ($dir -and -not $openssl) {
    foreach ($place in "usr\bin\openssl.exe", "mingw64\bin\openssl.exe") {
        $candidate = Join-Path $dir $place
        if (-not $openssl -and (Test-Path $candidate)) { $openssl = $candidate }
    }
    $dir = Split-Path $dir
}
if (-not $openssl) {
    Write-Host "Couldn't find openssl.exe, which comes with Git for Windows."
    exit 1
}

New-Item -ItemType Directory -Force $folder | Out-Null
$bytes = New-Object byte[] 24
[System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
$password = -join ($bytes | ForEach-Object { $_.ToString("x2") })
$private = Join-Path $folder "temporary-key.pem"
$public = Join-Path $folder "temporary-cert.pem"

& $openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 18250 -subj "/CN=MoBeReal" -keyout $private -out $public
& $openssl pkcs12 -export -name capsize -inkey $private -in $public -out $file -passout "pass:$password"
Remove-Item $private, $public -ErrorAction SilentlyContinue
if (-not (Test-Path $file)) {
    Write-Host "The key couldn't be made. The messages above say why."
    exit 1
}

# One line for GitHub: the password, a colon, and the key file as text.
$secret = $password + ":" + [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
Set-Content -Path $note -Value $secret -Encoding ascii
Set-Clipboard $secret
Write-Host ""
Write-Host "Done. The key is in: $folder"
Write-Host "The secret for GitHub is on the clipboard: paste it into a repository secret named ANDROID_KEY."
Write-Host "Keep a backup of that folder, and don't share it with anyone."
