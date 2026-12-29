# 0030. Protect editor saves and service identity

Accepted for 0.9.0.

The setup lock coordinates Troll writers but editors ignore it. Compare the
reviewed configuration again at publication. Preserve the actual displaced
file, including edits made after the last read, and report conflicts and
recovery locations. Avoid unguarded replaces and preserve a new file that
appears during first publication. Distinguish a registry commit with uncertain
durability from a failed operation before the commit.

Pin the registry path at service startup. A later retargeting of a path
alias must not silently redirect the running server. Before enabling a Linux
user unit, check the definition actually loaded by the manager against
the installed file. Reject stale definitions and unexpected overrides.
Preserve manager-specific restart checks and verify process identity and
registry after upgrade. The OS manager controls the service lifecycle.
