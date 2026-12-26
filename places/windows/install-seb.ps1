# Fetches a release of Safe Exam Browser from its makers' repository, checks its
# digest and its signature, and installs it.
param([string]$Tag, [string]$Name, [string]$Digest, [string]$Work, [string]$Log)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
New-Item -ItemType Directory -Force $Work | Out-Null
gh release download $Tag --repo SafeExamBrowser/seb-win-refactoring --pattern $Name --dir $Work --clobber
$file = Join-Path $Work $Name
$found = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
if ($found -ne $Digest) { throw "the digest of $Name is $found" }
$signature = Get-AuthenticodeSignature $file
"$Name $found signature $($signature.Status) of $($signature.SignerCertificate.Subject)"
if ($signature.Status -ne 'Valid') { throw "the signature does not hold" }
$process = Start-Process msiexec -ArgumentList '/i', "`"$file`"", '/qn', '/norestart', '/l*v', "`"$Log`"" -Wait -PassThru
"msiexec ended with $($process.ExitCode)"
Get-ChildItem 'C:\Program Files\SafeExamBrowser' -Recurse -Filter *.exe | ForEach-Object { "$($_.FullName) $($_.VersionInfo.ProductVersion)" }
