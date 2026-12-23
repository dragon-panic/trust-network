reader-unread = { $count ->
    [one] You have { $count } unread post.
   *[other] You have { $count } unread posts.
    }
reader-update = { $author } posted to { $feed }.
reader-time = Updated on { DATETIME($at, dateStyle: "long", timeStyle: "short") } UTC.
reader-hint = Copy the address of { $feed } to the clipboard.
host-cost = Pay { $provider } { NUMBER($amount) }?
host-post = Post publicly to { $feed }? Anyone can read and keep a copy. Cancel to keep the draft private.
