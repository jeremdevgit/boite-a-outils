# Réseau : cartes, adresses, DNS en cours et Wi-Fi. Lecture seule, sans droits administrateur.
$ads = @()
foreach ($a in @(Get-NetAdapter -ErrorAction SilentlyContinue | Sort-Object ifIndex)) {
  $cfg = $null; try { $cfg = Get-NetIPConfiguration -InterfaceIndex $a.ifIndex -ErrorAction Stop } catch {}
  $dns = @(); try { $dns = @(Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex -AddressFamily IPv4 -ErrorAction Stop | ForEach-Object { $_.ServerAddresses }) } catch {}
  $ads += , [ordered]@{
    name = [string]$a.Name; desc = [string]$a.InterfaceDescription; status = [string]$a.Status; media = [string]$a.PhysicalMediaType
    virtual = -not [bool]$a.HardwareInterface; speed = [int64]$a.Speed
    ipv4 = @($cfg.IPv4Address | ForEach-Object { [string]$_.IPAddress }); gateway = @($cfg.IPv4DefaultGateway | ForEach-Object { [string]$_.NextHop }); dns = @($dns | ForEach-Object { [string]$_ })
  }
}
# netsh écrit dans la page de code OEM de la console : on la lit comme telle (SSID accentués)
$wlan = ''
try {
  $oem = [Text.Encoding]::GetEncoding([Globalization.CultureInfo]::CurrentCulture.TextInfo.OEMCodePage)
  [Console]::OutputEncoding = $oem
  $wlan = (& (Join-Path ([Environment]::SystemDirectory) 'netsh.exe') wlan show interfaces 2>$null) -join "`n"
} catch {} finally { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) }
Out-Json @{ adapters = $ads; wlan = [string]$wlan }
