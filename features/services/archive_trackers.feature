Feature: The assigned IDS chooses a tracker for each authorized read

  Scenario: A move changes the preferred tracker without relisting a cached copy
    Given independent operators for a directory and two storage services
    Then the same signed recording opens through two trackers without disclosing the first purchase to the second

  Scenario: Supplier renewals populate a cold mirror
    Given independent operators for a directory and two storage services
    Then after the supplier and Jo leave an empty mirror learns the recording from renewals alone

  Scenario: Renewals reach a second fallback and return to the host
    Given independent operators for a directory and two storage services
    Then two overloaded trackers shed the recording and recovered operators resume without idle mirror traffic

  Scenario: A linked resource returns to the host before the first fallback recovers
    Given independent operators for a directory and two storage services
    Then a linked recording crosses two unavailable trackers and returns directly to the recovered host

  Scenario: X reaches only D while Z sees the primary and another eligible mirror
    Given independent operators for a directory and two storage services
    Then a buyer with an extra fallback can find a supplier after a local transport failure

  Scenario: One quiet hash renews without involving any other tracker
    Given independent operators for a directory and two storage services
    Then an idle supplier detects overload only at its next scheduled renewal
