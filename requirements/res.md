# Resources

What a session takes besides its runner: a board, a rig, a probe, the GPU of local runners. The organisation names them, each local or shared; a runner uses them, a role and a job need them. A local resource has a capacity, and its leases, waits and releases are records on the machine. What was decided: #382, and [docs/revision.md](../docs/revision.md).

| ID | Requirement | Ver | Status |
|---|---|---|---|
| WB-RES-1 | `docs/revision.md` shall hold the decisions of #382: the two kinds of resource, local and shared, and that the line is who shares it; where each is named, with its capacity; that a lease ends by its release or at its end time; that a queue is first come, first served; that a session's resources are taken all or none, in the order of their names; that only the records are kept, and waits and use are worked out from them; and that the records of a local resource are never pushed. Issue: #382. | I | Draft |
| WB-RES-2 | The README shall describe resources for a team: the organisation's `resources`, a runner's `uses`, what a role and a job need, that a session takes them all or none, and that a lease of a local resource is the machine's own word. Issue: #382. | I | Draft |
| WB-RES-3 | The organisation's file shall take `resources`, a map from the name of each resource to its fields, where `kind` is `local` or `shared`. Issue: #388. | T | Draft |
| WB-RES-4 | The organisation's file shall be refused, with the file and the place named, where a resource has no `kind`, a `kind` other than `local` or `shared`, or a key that is not known. Issue: #388. | T | Draft |
| WB-RES-5 | A runner of the organisation's file shall take `uses`, a list of the names of the resources a session on it takes, each once. Issue: #388. | T | Draft |
| WB-RES-6 | `watchbill.yml` shall take `resources`, a map from the name of a role to the list of names of the resources a session of that role needs, each once. Issue: #388. | T | Draft |
| WB-RES-7 | The plan's file, `.watchbill/plans/<plan>.yml`, shall take `resources`, the list of names of the resources the plan's jobs need, each once, accepted with the file by `wb accept`. Issue: #388. | T | Draft |
| WB-RES-8 | An organisation's file, a `watchbill.yml` and the plans' files that name no resource shall be read as before #388: no command says anything of resources and none writes a record of one. Issue: #388. | T | Draft |
| WB-RES-9 | `docs/words.md` shall have an entry for each word #388 adds: resource, `uses` and `resources` of a role or a plan. Issue: #388. | I | Draft |
| WB-RES-10 | A local resource of the organisation's file shall take `capacity`, the number of sessions that may hold it at once, a whole number of at least 1; with no `capacity`, it is 1. Issue: #391. | T | Draft |
| WB-RES-11 | The organisation's file shall be refused, with the file and the place named, where a `capacity` is not a whole number of at least 1. Issue: #391. | T | Draft |
| WB-RES-12 | When `wb start` takes a local resource, it shall write a lease, a record on this machine that names the plan, the role, the round, the runner, the runner's model and the end time of the lease. Issue: #391. | T | Draft |
| WB-RES-13 | The end time of a lease shall be the time it was taken, with the session's own `max_minutes` (the rule table's, or the lower one `watchbill.yml` sets for the role) and 10 minutes of grace after it. Issue: #391, #382. | T | Draft |
| WB-RES-14 | When the session of a lease ends, however it ends, `wb start` shall write a release, a record on this machine that names the lease. Issue: #391. | T | Draft |
| WB-RES-15 | A wait for a local resource shall be a record on this machine that names the plan, the role, the round, the resource and the time the wait began. Issue: #391. | T | Draft |
| WB-RES-16 | A lease shall hold its resource from the time it was taken until its release is recorded or its end time has passed, whichever is first; neither shall be written as a state, and both shall be worked out from the records each time they are asked. Issue: #391. | T | Draft |
| WB-RES-17 | Those who wait for a local resource shall be in the order of the times of their waits, the first first, and a wait shall end when a lease of the same plan, role and round is recorded after it. Issue: #391, #382. | T | Draft |
| WB-RES-18 | Who holds a local resource and who waits for it shall be the same each time they are worked out from the same records. Issue: #391. | T | Draft |
| WB-RES-19 | `wb` shall write each lease, wait and release once, and shall never change, write over or remove one. Issue: #391. | T | Draft |
| WB-RES-20 | Each lease, wait and release shall say in its text that it is this machine's own word, evidence of how the machine scheduled its sessions, and not proof of exclusive access. Issue: #391. | T | Draft |
| WB-RES-21 | The records of a local resource shall be seen by `wb` in every repository of this machine, so that a lease taken for a session of one repository holds the resource for the sessions of every other. Issue: #391. | T | Draft |
| WB-RES-22 | No command of `wb` shall push or post the records of a local resource. Issue: #391, #382. | T | Draft |
| WB-RES-23 | `docs/words.md` shall have an entry for each word #391 adds: capacity, lease, wait and release. Issue: #391. | I | Draft |
| WB-RES-24 | The README shall describe the capacity of a local resource, its leases, waits and releases, when a lease ends, and how who holds and who waits are worked out. Issue: #391. | I | Draft |
| WB-RES-25 | The records of a local resource shall be commits in a git repository of the machine's own, `<state>/watchbill/resources`, with no remote, on one ref to a resource, in the form of the records of a shared resource. Issue: #391, #382. | T | Draft |
| WB-RES-26 | Each lease, wait and release shall be signed with the key that signs the stamp of the same start, and shall count only where `.watchbill/signers` holds that key with the role `start`. Issue: #391. | T | Draft |
| WB-RES-27 | Where a resource that a session needs is taken, `wb run` shall write a wait for it, once, and start the session when the resource is free and its wait is the first. Issue: #391, #382. | T | Draft |
| WB-RES-28 | The organisation's file shall be refused, with the file and the place named, where a shared resource has `capacity`: how many may hold it is the organisation's system's to say. Issue: #388, #391. | T | Draft |
