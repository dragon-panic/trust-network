Feature: Households serve an indexed film to a paying member

  Scenario: A posting survives an interruption before membership activation
    Given three households with funded overlapping custody of an indexed film
    When the key service is unavailable between membership posting and activation
    Then Jo recovers one paid membership and its indexed share with Mira offline

  Scenario: One custodian enforces the remaining delivery ceiling across competing viewers of the same account
    Given Jo has paid 256 credits of a 1024 credit screening limit
    When two players each request another 512 credits for different households
    Then exactly one reservation survives and a hold and credential change leave only 256 available
    And returning the held reservation twice restores the same 768 available credits

  Scenario: The player buys a film from partial household inventories
    Given three households with funded overlapping custody of an indexed film
    When Jo starts the film and loses a household and the studio
    Then Jo finishes the exact cut and replay adds no membership or delivery charge

  Scenario: Jo accepts a second attempt while the first household waits for a receipt
    Given three households with funded overlapping custody of an indexed film
    When a failed cache write leaves one household at its acknowledgment limit
    Then a restart cannot spend again until Jo names the uncertain request
    When the clearer posts the replacement but its reply disappears
    Then replay recovers the same paid order and leaves the original fee reserved
    And losing every copy of the last block identifies it and preserves the playable prefix

  Scenario: A second member pays Jo for just the opening range
    Given three households with funded overlapping custody of an indexed film
    When Jo offers only his two cached blocks at two credits per KiB
    Then a second member needs his permit and pays Jo without increasing his delivery limit

  Scenario: A household announces the film during playback
    Given three households with funded overlapping custody of an indexed film
    When the bootstrap household leaves after the index and Carol begins advertising
    Then Jo finds Carol through a surviving tracker without restarting or buying the index twice
