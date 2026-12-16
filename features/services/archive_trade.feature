Feature: Each purchaser funds its own Archive order

  Scenario: A buyer loses the posting reply
    Given independent operators for a directory and two storage services
    Then a direct paid order survives a lost posting reply and a seller restart

  Scenario: Two simultaneous buyers earn the reseller one credit
    Given independent operators for a directory and two storage services
    Then two sales at two credits share one purchase at three and exhaust the operator budget

  Scenario: The intermediary bears an unsold purchase
    Given independent operators for a directory and two storage services
    Then an interrupted settlement and a cancelled sale leave the reseller one credit down

  Scenario: The reseller's last three credits are reserved when its supplier disappears
    Given independent operators for a directory and two storage services
    Then after restart the reseller can release the expired reservation once and buy a different block
