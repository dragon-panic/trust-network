Feature: The supplier renews signed inventory as protocol time advances

  Scenario Outline: The <tier> returns first after both preferred trackers report overload
    Then the supplier recovers through the <tier> first and lets both fallback leases expire

    Examples:
      | tier     |
      | primary  |
      | fallback |

  Scenario: The supplier restarts after a tracker stores a listing but loses the reply
    Then the restarted supplier retries the exact signed listing and stops after acknowledgment

  Scenario: A tracker is one second behind the supplier
    Then the tracker rejects a future issue and accepts the same bytes when its clock catches up

  Scenario: The tracker has spare capacity before its promised retry time
    Then the supplier waits through the signed cooldown and probes once at its deadline
