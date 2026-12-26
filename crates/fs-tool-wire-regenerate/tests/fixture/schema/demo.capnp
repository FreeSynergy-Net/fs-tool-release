@0xd1e2f3a4b5c6d7e8;

struct Greeting {
  text @0 :Text;
}

interface Hello {
  say @0 (to :Text) -> (greeting :Greeting);
}
