Feature: Moving one collection preserves its records and isolates its authority

  Scenario: A writer stays connected during the move
    Given Mira has an open watchlist circuit and a grant naming the first provider
    When the first provider freezes writes and the replacement verifies the export
    And the IRS switches the assignment at the expected revision
    Then the first provider rejects the next edit on the open circuit
    And the replacement rejects the first provider's grant
    When Mira obtains fresh authority at the replacement
    Then she reads identical signed bytes at the original address
    When Mira rotates her signing key after moving the watchlist
    Then she can verify the original entry and edit it only with her new key

  Scenario: Only the photo adjustments move
    Given Mira's photo, her recipe and Jo's rating are in separate collections
    When Mira moves the recipe and subscribes at the replacement
    Then the new snapshot links the recipe to the same photo revision
    And the photo and rating subscriptions continue from their existing cursors

  Scenario: A backup cannot establish what happened after its last revision
    Given the backup ends at revision 8 and the original host is unavailable
    When the replacement cannot establish the final revision
    Then it reports revision 8 as the last verified revision
    And it leaves writes suspended pending reconciliation
    When the source returns and supplies its final history through revision 9
    Then the replacement retains the missing removal and refuses the delayed edit
