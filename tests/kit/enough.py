"""How many chances it takes (the README says what a chance is) until a fault like those that `holds` really has shows in 19 of 20 cases. The report card measures it: `card.py LANGUAGE into=... rates=1` takes each check that the kit notices out of `holds`, one after the other, and counts.
Measured so far, chances for the middle fault and for nine of ten: C (24 checks) `dice` 154 and 544, `ways` 99 and 602, `numbers` 88 and 177, `memory` 136 and 273. Rust (22 checks) needs less: `dice` 7 and 64, `ways` 10 and 397, `memory` 10; nothing showed in `numbers`.
In the piece where it shows best, `dice` needs 32 in C and 1 in Rust for the middle one, and 177 and 13 for nine of ten. Nobody has measured it in Java and F#, so there the numbers are only borrowed.
Only the marks at the end read these numbers. What a unit writes down doesn't depend on them, so `parts.about` leaves this file out: if the card says something else one day, a long run can be judged again without running again. The kit's own test needs another look then (`only=self`)."""
ALL = 600  # all of `dice`, and all of `ways`: nine of ten faults
EACH = 30  # each kind of thing, room, wait and holder in `dice`: the middle one, in the piece where it shows best
SUMS = 300  # `numbers`, and `memory`: nine of ten
