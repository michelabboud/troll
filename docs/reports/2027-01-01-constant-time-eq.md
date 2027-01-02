# Session token comparison

The [crate index](https://index.crates.io/co/ns/constant_time_eq) listed
0.6.2 as the latest stable non-yanked release on 2027-01-01. Pin it directly.
Its Rust 1.66 minimum fits this workspace. The [source and issue tracker](https://codeberg.org/cesarb/constant_time_eq)
show a November release and no open issues during review. The
[RustSec database](https://github.com/RustSec/advisory-db/tree/main/crates)
had no entry for this package. The [BLAKE3 manifest](https://index.crates.io/bl/ak/blake3)
uses this version. The project tests instruction counts and offers an
Apache-2.0 option. Its build dependency rustversion is already locked.

The local black_box loop relies on optimizer behavior. A general cryptographic
library or subtle adds a larger API than the one comparison we need.
Use the dedicated byte comparison for fixed-length random credentials.
Length is public. This makes no claim about timing of the whole HTTP request.

## Browser authentication encoding

The [base64 index](https://index.crates.io/ba/se/base64) and Cargo list
0.23.1 as the current stable release. Pin that MIT or Apache-2.0 version
with alloc only, avoiding the default unsafe SIMD feature. The
[maintained repository](https://github.com/marshallpierce/rust-base64)
has over 750 stars and December updates. Reviewed open issues on stream
writer retries, formatting and decode buffers do not affect encoding a
short fixed credential in one call. [RUSTSEC-2017-0004](https://rustsec.org/advisories/RUSTSEC-2017-0004.html)
was patched in 0.5.2. Prefer the established encoder over maintaining a
local implementation. A full authentication framework would be excessive
for a single random per-start password checked on loopback.
