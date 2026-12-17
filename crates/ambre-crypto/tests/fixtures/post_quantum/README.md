# Post-quantum known answers

The two `.hex` files are this repository's own: written by the pinned `x-wing` 0.1.1 and `ml-dsa`
0.1.3, under the seed of the classical vectors, to catch a release that moves either scheme
(`ZK-069`). The `.txt` files hold `ZK-070`.

The `.txt` files are official vectors, one value per line, copied unchanged:

| File | Source | Lines |
| :-- | :-- | :-- |
| `xwing_draft_case_0.txt` | `dconnolly/draft-connolly-cfrg-xwing-kem`, `spec/test-vectors.json`, first case, branch `main` as read on 2026-12-17 (draft dated 2026-09-23) | `sk`, `pk`, `eseed`, `ct`, `ss` |
| `mldsa65_acvp_keygen_tc_2.txt` | `usnistgov/ACVP-Server`, `gen-val/json-files/ML-DSA-keyGen-FIPS204/internalProjection.json`, ML-DSA-65, `tcId` 2 | `seed`, `pk` |
| `mldsa65_acvp_sigver_tc_<n>.txt` | the same repository, `ML-DSA-sigVer-FIPS204/internalProjection.json`, ML-DSA-65, external interface, pure, `tcId` 32, 40 and 44 | `pk`, `message`, `context`, `signature`, `testPassed` |

Licences: the X-Wing vectors are part of an IETF Internet-Draft repository, whose contributions
fall under BCP 78 and the IETF Trust Legal Provisions; code components such as test vectors carry
the Simplified BSD License. The ACVP vectors are work of NIST employees, not subject to copyright
protection within the United States, as the repository's README states.
