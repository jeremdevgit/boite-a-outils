# Batterie : capacité d'origine et actuelle, cycles. Lecture seule. Un PC de bureau (sans batterie) renvoie present = $false.
$bat = @(Get-CimInstance -ClassName Win32_Battery -ErrorAction SilentlyContinue)
if (-not $bat.Count) { Out-Json @{ present = $false }; return }
$design = 0L; $full = 0L; $cycles = 0L; $denied = $false
try { foreach ($s in @(Get-CimInstance -Namespace root\wmi -ClassName BatteryStaticData -ErrorAction Stop)) { $design += [int64]$s.DesignedCapacity } } catch { $denied = $true }
try { foreach ($f in @(Get-CimInstance -Namespace root\wmi -ClassName BatteryFullChargedCapacity -ErrorAction Stop)) { $full += [int64]$f.FullChargedCapacity } } catch { $denied = $true }
try { foreach ($c in @(Get-CimInstance -Namespace root\wmi -ClassName BatteryCycleCount -ErrorAction Stop)) { $cycles = [Math]::Max($cycles, [int64]$c.CycleCount) } } catch {}
Out-Json @{ present = $true; name = [string]$bat[0].Name; charge = [int]$bat[0].EstimatedChargeRemaining; charging = ([int]$bat[0].BatteryStatus -in 2, 6, 7, 8, 9); design = $design; full = $full; cycles = $cycles; denied = ($denied -and $design -eq 0) }
