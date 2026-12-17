Feature: Publishers choose when to change the ciphertext layout
  Scenario: A new host and a new supplier serve an unchanged signed revision
    Given independent operators for a directory and two storage services
    Then an edition survives a host, tracker and supplier change and rejects a different root for the same bytes

  Scenario: A cold reader needs a public path even when all its leaves remain in stock
    Given independent operators for a directory and two storage services
    Then Z finds two opening blocks at X and obtains the other path from Y until Y leaves

  Scenario: An edit replaces one independent passage
    Given independent operators for a directory and two storage services
    Then Jo checks two joined recording revisions with separate keys and reuses unchanged passages

  Scenario: Two local packages pin one interface library
    Given independent operators for a directory and two storage services
    Then removing Files preserves Viewer and its separately retained library after a single download
