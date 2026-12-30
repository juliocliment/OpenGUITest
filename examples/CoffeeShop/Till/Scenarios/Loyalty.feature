Feature: Loyalty card
  Whoever has the card of the shop pays 10% less.

  Background:
    Given an empty order

  Scenario Outline: The discount goes on the whole order
    When the customer asks for <quantity> of "<drink>"
    And the customer shows the loyalty card
    Then the total is "<total>"

    Examples:
      | quantity | drink      | total |
      | 1        | Latte      | 2.52  |
      | 3        | Cappuccino | 8.10  |
