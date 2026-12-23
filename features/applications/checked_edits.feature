Feature: One private letter under an owner who can write two collections
  The trial host holds the owner's signer and opens both restricted circuits.
  The guest can propose an edit using only its instance reference.

  Scenario Outline: Approving one way to edit does not approve another
    Given Mira's notes and medical collections share a provider and a private outer schema
    When the host permits a <mode> edit of Friday in notes
    Then the provider sees one limited submission and no other editor calls
    And a foreign reference, replacement record and helper lookup stop at the host
    And changing the adapter, delegating an instruction or retrying as Jo cannot use that permission
    And the other collection's valid reply never reaches the guest
    And only the selected letter has the proposed new private value

    Examples:
      | mode         |
      | host-sealed  |
      | guest-sealed |
