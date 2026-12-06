# Winget manifests for troll

These WinGet 1.12 manifests package the `x86_64-windows.zip` portable release archive (`troll.exe`).

## Local validation and install on Windows

```powershell
winget validate --manifest packaging/winget
winget install --manifest packaging/winget
```

## Submitting to `microsoft/winget-pkgs`

Copy these three YAML files to:
`manifests/m/MichelAbboud/Troll/<version>/` in a fork of `microsoft/winget-pkgs` (or run `wingetcreate update MichelAbboud.Troll --version <version> --urls https://github.com/michelabboud/troll/releases/download/v<version>/troll-v<version>-x86_64-windows.zip --submit`).
