# Contributing

Start with [architecture](ARCHITECTURE.md), the [design](PortC_Software_Design_Document.html), [known limits](LIMITATIONS.md) and the [test guide](TESTING.md). Work against trusted fixtures and keep actual client code, logs and credentials out of commits.

1. Define the observation boundary, admitted C domain and counterexample before extending a rule. Include a positive input, an adversarial near miss and a behavior-changing mutation.
2. Implement general structural or semantic conditions. Never select a translation by name, benchmark path or expected answer. Carry assumptions, reasons for abstention and source spans through the core API. Avoid unsafe output. Document each required low-level safety condition.
3. Preserve deterministic ordering and compare a clean store with a reused one. Change the schema or cache identity when stored semantics change. Keep diagnostics separate from semantic digests.
4. Run `bash scripts/check.sh`. For new transformations, freeze the rules and register a held-out target before inspecting it. Report denominators, manual setup, build errors and failures.
5. Update the design, status, decision records and changelog. Rebuild the HTML with `python3 docs/render.py` and inspect it offline. Link to public upstream sources instead of adding external code without license review.

Keep CI inputs local. The external transfer suite is an explicit opt-in operation. Report potential correctness issues with a minimal reproducer and its exact build configuration. Do not publish proprietary sources or evidence stores.
