Feature: Two writers contribute to Mira's private collections

  Scenario Outline: A missing answer does not duplicate a batch
    Given Mira admits two writers to a private <collection> log with room for 9 batches
    When both writers send their first observation at once with opposite clock offsets
    Then each gets its own receipt and neither can inspect or edit the other's contribution
    And the second writer cannot exceed its byte or rate allowance
    When the first writer confirms through batch 6 and loses the answer to batch 7
    And the provider restarts and accepts batch 8
    Then two concurrent retries recover the original receipt for batch 7
    And changing one member conflicts and batch 9 finds the log full
    And Mira recovers both streams in the same order after another restart

    Examples:
      | collection |
      | activity   |
      | weather    |

  Scenario: Independent appends and conditional freezes at the same index
    Given Mira admits two writers to a private activity log with room for 9 batches
    And Mira brings the activity and weather logs independently to index 41
    When the writers race to append to activity and both replies disappear
    Then they recover commits 42 and 43 without advancing either log
    When two instructions race to freeze weather at 41
    Then one freezes at 42 and changing its precondition conflicts

  Scenario: The signer and the submitter need separate authority
    Given Mira admits two writers to a private activity log with room for 9 batches
    When the writers try the wrong caller, a delegate signature, a gap and a malformed member
    Then only the approved caller and exact batch consume sequence 1
    When Mira and the first writer rotate their keys
    Then the live grant still works with current credentials
    When the first writer races a signed append against Mira withdrawing its grant
    Then the committed order settles the race and the open circuit loses all append rights
    And a fresh grant cannot reopen that stream after restart

  Scenario: Readers follow one stream across an interruption
    Given Mira admits two writers to a private weather log with room for 9 batches
    And Jo can read and follow one station while the other station can only follow it
    When two readings arrive and Jo stops after the first page
    And an older reading arrives from the hidden station and the provider restarts
    Then the repeated page and notices reveal no hidden change
    When a new reading arrives before Jo finishes the snapshot
    Then Jo and Mira agree at the saved cutoff and see the new reading once
    And withdrawal ends reads and notices on the open connections

  Scenario: Review an interrupted save and a simulated purchase after disconnecting
    When Mira repeats the work with session recording, laptop storage and a hosted two-device log
    Then every offline review counts two save attempts, one accepted edit and one 49 credit purchase
    And the hosted readers agree after repeated synchronization without another call

  Scenario: A phone returns after Mira replaces Tuesday's detail and moves the log
    Given Mira admits two writers to a private activity log with room for 9 batches
    When the provider stops before and after accepting Tuesday's summary
    Then Tuesday's unanswered request survives as a total and the old cursor expires
    When the phone delivers Tuesday's purchase late and loses the answer
    Then the mixed history and the revised summary each show one 49 credit purchase
    When Mira moves the retained log with a writer circuit open and retries the interrupted handoff
    Then the phone recovers the original receipt without restoring detail
    And clearing one disconnected review preserves the other copy, the outbox and a private draft

  Scenario: An expired receipt after a weather station moves
    Given Mira admits two writers to a private weather log with room for 9 batches
    When the first station loses a reply and Mira retires that reading but keeps the next one
    And Mira moves the retained log with a writer circuit open and retries the interrupted handoff
    Then the expired reading stays unresolved and the reauthorized station adds one new reading
