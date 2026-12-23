@optional
Feature: Participants can procure application capabilities independently
  These concrete offer, evidence and dispute rules are choices for the lab.
  They leave the village free to communicate when no one buys the extra service.

  Scenario: Discovery indexes an opted-in service descriptor
    Given a runner whose signed descriptor is hosted by its IDS
    When the runner publishes that descriptor to a discovery provider
    Then a search for its function profile returns the original signed descriptor
    And finding the listing grants the observer no circuit
    When the runner replaces the listing and the discovery provider restarts
    Then concurrent retries of the first listing leave the replacement visible
    And the runner can deliberately restore the original listing

  Scenario: A reputation reference has an issuer and a limited observation
    Given a reader's signed acknowledgment of a particular file
    When two relying parties review it using different recognition policies
    Then only the party recognizing the reader credits that pickup
    And the reference still identifies the reader and the observed output

  Scenario: An insurer recognizes the loss assessor named in its policy
    Given coverage for one reservation with an indemnity limit of 15 credits
    When the named assessor records a covered loss of 20 credits
    Then the insurer recognizes an indemnity of 15 credits for that reservation
    And another assessor cannot trigger the policy

  Scenario: A relay can queue opaque messages on a bounded private route
    Given an explicitly authorized relay with room for one message
    When it accepts a circuit frame while delivery is delayed
    Then its queue receipt records admission and the service has processed zero requests
    And delivery through the relay yields the same authenticated response as direct delivery

  Scenario: A subscription follows revisions under an existing relationship
    Given a reader subscribed to a collection after the first revision
    When the publisher advances the collection twice
    Then the reader receives the two later editions in revision order
    And a pinned reference still identifies the first edition
