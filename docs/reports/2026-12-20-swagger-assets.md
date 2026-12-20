# Swagger UI browser assets · 2026-12-20

Use the Apache-2.0 upstream [Swagger UI 5.36.0 release](https://github.com/swagger-api/swagger-ui/releases/tag/v5.36.0)
and [npm tarball](https://registry.npmjs.org/swagger-ui-dist/-/swagger-ui-dist-5.36.0.tgz).
The registry latest and upstream release matched. Verified npm SHA-512 in base64
`Lt6/Kb0gXmLdiabLhvso4VdJP9V7qJWB0zh0gzeXUV3+CMOTzMmvpJRSXN7EAjfwixwmoi9ezDbLHiexC7lA9A==`.
Extracted the bundle and CSS without running npm installation hooks. Stored lossless
gzip copies with zero timestamp under crates/troll/web/swagger alongside upstream
license notices. No JavaScript build tooling is needed. The About artwork copies
docs/assets/readme/hero.webp under the repository license.

[Upstream issues](https://github.com/swagger-api/swagger-ui/issues) show ongoing
maintenance including work on browser distribution and concerns around exposing
authorization in curl snippets. The npm package has millions of weekly downloads.
Checked [published advisories](https://github.com/swagger-api/swagger-ui/security/advisories)
including URL selection. Use a fixed same-origin spec, no external validator,
no query configuration, no dashboard token in the documentation page, and no
persistent authorization. Do not paste credentials into public reports.
A custom HTML viewer avoids vendoring but lacks requested Swagger UI compatibility.
A CDN prevents offline use. Recheck the release and advisories before every update.
