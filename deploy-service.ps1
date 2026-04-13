param(
    [string]$ServiceName = "WslOpenCodeAgent",
    [string]$BinaryPath = "C:\absolute\path\wsl_opencode_agent.exe",
    [string]$Distro = "arch",
    [string]$WslUser = "wwwhynot3",
    [string]$Hostname = "0.0.0.0"
)

$DefaultBinPath = "`"$BinaryPath`""
$ParameterizedBinPath = "`"$BinaryPath`" -d $Distro -u $WslUser -h $Hostname -w"

Write-Host "Default registration:"
Write-Host "sc.exe create $ServiceName binPath= $DefaultBinPath start= auto"
sc.exe create $ServiceName binPath= $DefaultBinPath start= auto

Write-Host ""
Write-Host "Registration with service arguments:"
Write-Host "sc.exe create ${ServiceName}WithArgs binPath= $ParameterizedBinPath start= auto"
sc.exe create "${ServiceName}WithArgs" binPath= $ParameterizedBinPath start= auto

Write-Host ""
Write-Host "Configuring 5-second restart policy:"
Write-Host "sc.exe failure $ServiceName reset= 0 actions= restart/5000/restart/5000/restart/5000"
sc.exe failure $ServiceName reset= 0 actions= restart/5000/restart/5000/restart/5000

Write-Host "sc.exe failure ${ServiceName}WithArgs reset= 0 actions= restart/5000/restart/5000/restart/5000"
sc.exe failure "${ServiceName}WithArgs" reset= 0 actions= restart/5000/restart/5000/restart/5000
