Feature: A signed indexed film can exceed the 16 MiB archive limit

  Scenario: Seek, resume and replay an indexed film from a verified cache
    Given a forty-second indexed film in the publisher's private staging store
    When the player seeks twice and finishes an interrupted indexed file
    Then the indexed cut decodes exactly and a cached replay uses no source blocks

  Scenario: Invalid playback ranges and damaged indexes stop playback
    Given a forty-second indexed film in the publisher's private staging store
    When the player requests a range beyond the indexed film
    Then a corrupted index also fails before emitting any media

  Scenario: Only one consistent AV1 and Opus profile can be published
    Given a local playlist of WebM cuts
    Then the archive and index refuse other codecs, changed headers and incomplete cuts before publication
