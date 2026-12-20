# Works out and applies the version of a release.
#
#   tools\release-version.ps1 -Next patch|minor|major [-Tags v0.1.0,v0.2.0]
#       Prints the version after the highest vX.Y.Z tag (all local tags when
#       -Tags is omitted; 0.0.0 when there is none), bumped as asked.
#   tools\release-version.ps1 -FromTag v1.2.3
#       Prints 1.2.3, or fails if the tag is not vX.Y.Z.
#   tools\release-version.ps1 -Apply 1.2.3
#       Writes the version into Cargo.toml and Cargo.lock, so the build and
#       `wallpaper-dashboard --version` carry it. Nobody edits it by hand.
[CmdletBinding(DefaultParameterSetName = 'Next')]
param(
    [Parameter(ParameterSetName = 'Next', Mandatory)]
    [ValidateSet('patch', 'minor', 'major')]
    [string]$Next,
    [Parameter(ParameterSetName = 'Next')]
    [string[]]$Tags,
    [Parameter(ParameterSetName = 'FromTag', Mandatory)]
    [string]$FromTag,
    [Parameter(ParameterSetName = 'Apply', Mandatory)]
    [string]$Apply
)
$ErrorActionPreference = 'Stop'
$semver = '^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$'

switch ($PSCmdlet.ParameterSetName) {
    'FromTag' {
        if ($FromTag -notmatch $semver) { throw "tag '$FromTag' is not vMAJOR.MINOR.PATCH" }
        "$($Matches[1]).$($Matches[2]).$($Matches[3])"
    }
    'Next' {
        if (-not $PSBoundParameters.ContainsKey('Tags')) { $Tags = @(git tag --list 'v*') }
        $versions = foreach ($tag in $Tags) {
            if ($tag -match $semver) { [version]"$($Matches[1]).$($Matches[2]).$($Matches[3])" }
        }
        $latest = $versions | Sort-Object -Descending | Select-Object -First 1
        if (-not $latest) { $latest = [version]'0.0.0' }
        switch ($Next) {
            'major' { "$($latest.Major + 1).0.0" }
            'minor' { "$($latest.Major).$($latest.Minor + 1).0" }
            'patch' { "$($latest.Major).$($latest.Minor).$($latest.Build + 1)" }
        }
    }
    'Apply' {
        if ("v$Apply" -notmatch $semver) { throw "version '$Apply' is not MAJOR.MINOR.PATCH" }
        # Only the [package] version (the first one) and our own lock entry.
        $toml = [IO.File]::ReadAllText("$PWD\Cargo.toml")
        $toml = ([regex]'(?m)^version\s*=\s*"[^"]*"').Replace($toml, "version = `"$Apply`"", 1)
        [IO.File]::WriteAllText("$PWD\Cargo.toml", $toml)
        $lock = [IO.File]::ReadAllText("$PWD\Cargo.lock")
        $pattern = '(?m)(^name = "wallpaper-dashboard"\r?\nversion = )"[^"]*"'
        if ($lock -notmatch $pattern) { throw 'Cargo.lock has no wallpaper-dashboard entry' }
        $lock = ([regex]$pattern).Replace($lock, "`${1}`"$Apply`"", 1)
        [IO.File]::WriteAllText("$PWD\Cargo.lock", $lock)
        "Set version $Apply"
    }
}
