# Publie FANAL sur GitHub, sans les anciens executables ; ce depot-ci n'est pas modifie.
#   powershell -ExecutionPolicy Bypass -File outils\publier.ps1 -Compte <nom>             prepare la copie, n'envoie rien
#   powershell -ExecutionPolicy Bypass -File outils\publier.ps1 -Compte <nom> -Envoyer    envoie (depot public ; ajouter -Prive pour un depot prive)
# Seul le compte nomme sert, le temps du script : le compte gh actif ne change pas. Dans la copie, il signe tous les commits.
param([Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9-]+$')][string]$Compte, [switch]$Envoyer, [switch]$Prive)
$ErrorActionPreference = 'Stop'
function Invoke-Git { & git @args; if ($LASTEXITCODE) { throw "git $($args -join ' ')" } }

$racine = Split-Path $PSScriptRoot
$copie = Join-Path $racine 'target\github'
$depot = "$Compte/fanal"
$jeton = $env:GH_TOKEN
Push-Location $racine
try {
    if (Invoke-Git status --porcelain --untracked-files=no) { throw 'Des changements ne sont pas encore dans un commit.' }
    $tag = 'v' + (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value

    $env:PUB_NOM = $Compte
    $env:PUB_MAIL = "$Compte@users.noreply.github.com"
    if ($Envoyer) {
        $env:GH_TOKEN = $null
        $env:GH_TOKEN = & gh auth token --hostname github.com --user $Compte
        if ($LASTEXITCODE -or -not $env:GH_TOKEN) { throw "gh ne connait pas le compte $Compte : gh auth login" }
        $qui = & gh api user --jq '.login, .id'
        if ($LASTEXITCODE) { throw 'gh api user' }
        $login, $id = $qui
        if ($login -ne $Compte) { throw "Le jeton est celui de $login, pas de $Compte : rien envoye." }
        $env:PUB_NOM = $login
        $env:PUB_MAIL = "$id+$login@users.noreply.github.com"
    }

    # la reecriture garde les dates : memes commits a chaque fois, donc un envoi suivant s'ajoute au precedent
    if (Test-Path $copie) { Remove-Item -Recurse -Force $copie }
    Invoke-Git clone -q --no-local --single-branch --branch main $racine $copie
    Set-Location $copie
    # tags simples : un tag annote garderait le nom de son auteur
    foreach ($t in Invoke-Git tag) { Invoke-Git tag -f $t "$t^{commit}" | Out-Null }
    if (-not (Invoke-Git tag -l $tag)) { Invoke-Git tag $tag }
    $env:FILTER_BRANCH_SQUELCH_WARNING = '1'
    $signer = 'export GIT_AUTHOR_NAME=$PUB_NOM GIT_AUTHOR_EMAIL=$PUB_MAIL GIT_COMMITTER_NAME=$PUB_NOM GIT_COMMITTER_EMAIL=$PUB_MAIL'
    Invoke-Git filter-branch --env-filter $signer --index-filter 'git rm -q --cached --ignore-unmatch Fanal.exe' --tag-name-filter cat '--' main --tags | Out-Null
    Invoke-Git remote remove origin
    Invoke-Git for-each-ref --format='%(refname)' refs/original | ForEach-Object { Invoke-Git update-ref -d $_ }
    Invoke-Git reflog expire --expire=now --all
    Invoke-Git gc -q --prune=now
    if (Invoke-Git log --all --oneline '--' Fanal.exe) { throw 'Un executable reste dans la copie : rien envoye.' }
    $signatures = @(Invoke-Git log --all --format='%an <%ae>%n%cn <%ce>' | Sort-Object -Unique)
    if ($signatures.Count -ne 1 -or $signatures[0] -ne "$env:PUB_NOM <$env:PUB_MAIL>") { throw "Autre signature dans la copie : $signatures" }
    Write-Host "Copie prete : $copie ($tag, $(Invoke-Git rev-list --count main) commits signes $signatures)"
    if (-not $Envoyer) { Write-Host 'Rien envoye. Ajouter -Envoyer pour publier.'; exit 0 }

    $ErrorActionPreference = 'Continue'
    & gh repo view $depot --json name *> $null
    $existe = $LASTEXITCODE -eq 0
    $ErrorActionPreference = 'Stop'
    if (-not $existe) {
        $vue = if ($Prive) { '--private' } else { '--public' }
        & gh repo create $depot $vue --description 'Survie et construction en voxels, ou la lumiere est une matiere'
        if ($LASTEXITCODE) { throw 'gh repo create' }
    }
    # dans la copie, seul gh repond a git, avec le jeton ci-dessus : aucun mot de passe garde ailleurs ne sert
    Add-Content .git\config "[credential `"https://github.com`"]`n`thelper =`n`thelper = !gh auth git-credential"
    Invoke-Git remote add origin "https://github.com/$depot.git"
    Invoke-Git push origin main
    # GitHub ignore les tags envoyes par plus de trois : la nouvelle version part seule, c'est elle qui lance la publication
    $anciens = Invoke-Git tag | Where-Object { $_ -ne $tag }
    Invoke-Git push -q origin @anciens
    Invoke-Git push origin $tag
    Write-Host "Envoye. Construction et essais : https://github.com/$depot/actions - puis la version : https://github.com/$depot/releases"
} finally {
    $env:GH_TOKEN = $jeton
    Pop-Location
}
