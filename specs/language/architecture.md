# LANG-ARCH-001 · Project architecture · 0.5 · Draft

## Goal and terminology
The owner requires direct and transitive dependency analysis and a composition root for binding implementations. This first proposal covers the module graph within one project. A layer groups explicitly named modules. A dependency is allowed when the target is in the same layer or the source layer names the target layer. A composition root is the module responsible for selecting providers of imported contracts.

## Syntax

One optional, standalone `.spec.axv` file uses the usual four-space layout. It has no module header or imports. Every layer lists its modules, dependencies and effect ceiling exactly once. Use comma-separated names and `none` for an empty dependency or effect list.

```text
architecture Quotes
    layer Contracts
        modules quotes.api
        dependencies none
        effects none
    layer Service
        modules quotes.service
        dependencies Contracts
        effects none
    layer Entry
        modules app
        dependencies Service, Contracts
        effects Console.Write
    composition root app
        bind quotes.api.Quote to quotes.service
```

## Rules
1. Without a policy, retain LANG-FOUND-004. With a policy, every nonempty project file, including example fixtures, must belong to a named module. Assign every module exactly once. Reject unknown modules, layers, effects, duplicate rules, duplicate names and self dependencies. The built-in prelude is outside this graph.
2. Count imports even when unused. Combine all files in a module. Use a single edge per ordered module pair. Apply the source layer allowlist at every distance, even through same-layer modules. Existing visibility checks and the module cycle ban always apply. Layer declarations are permissions and introduce no dependencies by themselves.
3. Each function and contract permission must fit its layer ceiling. A provider inherits the operation permissions and must also fit its own layer. Existing transitive call checks apply even in a layer that permits console output. An import alone performs no effects.
4. Require a single explicit binding for every cross-module implementation. It must name the qualified operation and actual implementing module. The provider imports the public operation. The root gains an edge to the provider, except when it is itself the provider. A caller importing the contract keeps its dependency on that contract. A binding cannot add a reverse import to the contract module. Forbid stale bindings. A root is optional when no cross-module bindings exist. If declared, it must exist, host main when present, and have no incoming imports.
5. On violation, locate the offending source and related rule. Report a shortest forbidden path in deterministic order. Successful checks and verification expose static architecture evidence separately from solver counts.

## Acceptance and limits
In the example, removing Contracts from Entry forbids the path app → quotes.service → quotes.api even without a direct import. Test incorrect or missing providers, unlisted modules, unused imports, effect ceilings, cycles, private exports and projects without a policy. Preserve the verified transfer and its 19 solver obligations. See the architecture integration tests and CLI tests.

This proposal covers static imports and composition in a single closed project. Package graphs, dynamic dispatch, information flow, resource capabilities and runtime isolation remain outside its scope.
