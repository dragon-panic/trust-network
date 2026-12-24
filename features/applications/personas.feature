Feature: A participant controls which identity each application sees

  Scenario: Independent identities on one network
    Given a new tn identity enrolled independently at two networks
    And a second persona enrolled at the village
    When the participant rotates only the village key and loses the result
    Then the second persona retains its own credential and separate access

  Scenario: Local names stay with the subject and network
    Given a new tn identity enrolled independently at two networks
    And a second persona enrolled at the village
    When both personas reuse names for collections, groups, defaults and bookmarks
    Then concurrent browsers, overrides and restarts preserve the selected state

  Scenario: Two programs request a signer
    Given separate calendar and publisher executables
    When each asks the participant to select a persona
    Then each signs only as its selection within its policy

  Scenario: Two editors share an executable and persona
    Given separate calendar and publisher executables
    When the calendar requests two concurrent signatures for different editors
    Then the host can attribute each result and the agent records only the program

  Scenario: A viewer and an editor share one trusted host
    Given separate calendar and publisher executables
    When one host starts concurrent read and edit tasks and switches persona
    Then the agent enforces each task and records the edit confirmations

  Scenario: First use without a default
    Given separate calendar and publisher executables
    When the participant creates, declines, times out and remembers choices
    Then only remembered access survives restart

  Scenario: The agent limits introductions independently of persona selection
    Given separate calendar and publisher executables
    When the agent blocks one provider and asks about the other
    Then one use and an unlocked session expire while signature confirmation remains

  Scenario: Switching two pen names
    Given separate calendar and publisher executables
    When the manager switches and unbinds the publisher's pen names
    Then Notes and Quill lose their handles and the calendar keeps its access

  Scenario: A caller cannot select by guessing
    Given separate calendar and publisher executables
    When a caller supplies names, pinned credentials and another program's handle
    Then hidden identities stay private and unknown programs cannot prompt

  Scenario: Disclose a photo through a signed rating
    Given Jo has bookmarked Mira's photo and pinned its first revision
    When the participant declines then approves a rating linking both personas
    Then the rating exposes only its links and following requires separate access

  Scenario: Spend as a different auditor
    Given the same signed inventory is available from a file and Mira's IDS
    And the auditor has the receipt and no private ticket
    When the inventory reader declines cross-persona dispatch
    Then no block has been purchased by the auditor
    And explicit cross-persona dispatch charges only the auditor

  Scenario: Home and Workshop happen to use the same network GUID
    Given separate calendar and publisher executables
    When the same host remembers separate personas under two different issuer keys
    Then each selection survives restart and refuses the other directory and task route
