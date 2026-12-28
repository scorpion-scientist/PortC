# ADR 2 • Separate scopes and observable checks

**Accepted for 0.1.0.** Build an isolated candidate package and a second package containing only eligible functions with successful observations and accepted callees. Keep the public C ABI and source unchanged. A no-input executable can be checked separately with process observations. Reject counterexamples and retain incomplete or ambiguous evidence for inspection.

The earlier studies found that identity and failure paths can differ even with equal scalar returns. This design avoids treating compilation, a single successful trace or whole-file parsing as behavioral coverage. The cost is repeated compiler work. Evaluate batching with independent controls. Do not weaken the observer to obtain speed.
