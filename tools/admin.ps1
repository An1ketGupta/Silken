# The maintainer's page: problems, ideas, downloads and visitors of the public repository. Runs only on this PC.
# Without anything it opens the page. --token saves a GitHub token, --daily counts once a day, --remove undoes both.
$ErrorActionPreference = 'Stop'
$python = Get-Command python -All -ErrorAction SilentlyContinue | Where-Object { $_.Source -notlike '*\WindowsApps\*' } | Select-Object -First 1
if (-not $python) { 'This needs Python 3.10 or later, from https://www.python.org'; exit 1 }
& $python.Source "$PSScriptRoot\admin\admin.py" @args
exit $LASTEXITCODE
