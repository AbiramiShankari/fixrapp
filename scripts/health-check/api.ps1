$response = Invoke-RestMethod -Uri 'http://127.0.0.1:8080/api/v1/health' -TimeoutSec 5
$response | ConvertTo-Json
if ($response.api -ne 'healthy') { exit 1 }
