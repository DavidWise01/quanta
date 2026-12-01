# ALCHEMICAL-141R — authenticated durable integration

The public append interface acquires a cooperating-writer lock, reads a bounded
snapshot, stages an authenticated envelope, appends and synchronizes it,
then compares the complete expected bytes and independently replays the result.
It also reopens the named path and compares bytes before releasing the lock.

Quarantine begins before the first attempted write and remains on any
write, sync, postwrite read, byte, authentication, head, or named-path failure.
A failed authenticated replay of the original snapshot also retains the lock.
Prewrite admission failures on an otherwise valid history release the lock.

The returned receipt is not an external signed commit receipt. The supplied
highwater must originate from trusted custody; this interface does not advance
it. Cooperative lock ownership, filesystem aliases, path races, directory
durability, process termination, and power-loss behavior remain unqualified.
No automatic truncation or lock reclamation is permitted.

Authority HOLD. .dlw
