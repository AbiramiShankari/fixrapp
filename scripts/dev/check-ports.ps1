$ports = 3000,8080,8081,8082,8083,3306
foreach ($port in $ports) { $owner = Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue; if ($owner) { Write-Output "$port IN USE pid=$($owner.OwningProcess -join ',')" } else { Write-Output "$port AVAILABLE" } }
