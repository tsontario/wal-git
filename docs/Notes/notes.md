# Notes

This file is an ongoing notepad for my work, written by a human, not agents. It is meant to capture my day to day
thinking and serve as a bit of a stream-of-consciousness history of the process of building this system.

# December 12, 2026

Focus: FakeWalStore tests and implementation

I've been spending the last few hours at night just getting the tests and implementation for FakeWalStore to pass. It's
pretty straightforward, but I did go back and forth on some interface questions, such as making the decision to keep
ETag private, so they can't be constructed outside the crate. This makes it more painful to test with integration tests,
but I like the boundary it provides (only the crate owns ETag creation).

I still have a few test cases to finish up, but it's almost done. I'm not sure what I should work on next. I would like
to get something up and running, but appreciate there is likely some more boilerplate to have to build up. Once the
FakeWalStore is done, the next step will be to wire up the basic Git server and then start building up the entire flow:

- Receive git operation
- Make local objects
- Write entry in stable storage
- CAS update index
- Update local state

There's a lot to do there :) Then I also need to think about how to start getting this deployed! I'm thinking Docke

# December 13, 2026

Focus: FakeWalStoreTests and implementation

I spent the night finishing up the remaining tests and adding some polish. Tangentially, I spent some time configuring
Rust Rover to properly format and clean up imports on save so I don't have to worry about dealing with that manually.

I took a foray into concurrent execution, though admittedly for FakeWalStore the test is a bit non-deterministic. Still,
I learned about how the borrow checker works for dealing with using variables across tasks and how you need to be
careful. We used 2 techniques: Arc and cloning. Cloning is the simpler piece: for simple fields like Strings and Byte
arrays, or simple structs (ETag, for example), you can simply clone them before passing them off to an async task: then
they are self-enclosed and not referencing anything shared. Arc is used for referencing the intrinisically concurrent
components: in this case, the store itself. The tokio-flavored Arc (Atomically referenced counter) provides shared
ownership across async tasks, allowing us to reference it across them and still satisfy the borrow checker.