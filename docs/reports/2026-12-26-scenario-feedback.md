# Running two versions of a service side by side

A December 17 field report describes ten comparison scenarios against
a temporary TypeScript server alongside a permanently claimed Rust
server. The following names and ports are synthetic. This is a summary
of consumer feedback, separate from release qualification.

1. Check the existing server with `troll check 11340 --json`. Confirm
   the expected project, component and role before using the port.
2. Run `troll lease --project comparison --purpose scenarios --for 2h --json`.
   Save the returned port and `leased_at` together. The response also
   supplies the tag and expiration.
3. After the scenarios, shut down the temporary server you started.
   Release its reservation with `troll release "$port" --leased-at "$leased_at" --json`.

The consumer reported that the guide matched these commands. Server
startup and a test timeout accounted for most of the wait. Lease duration
was ample. Manual teardown took two steps because releasing a reservation
leaves the process running. For a foreground child, `troll with` can
manage allocation and attempt release on exit.
