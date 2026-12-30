Feature: Coffee that is running out
  With 10 kilos or less it is time to buy.

  Background:
    Given the stock of the beginning

  Scenario: Buying is enough
    When 5 kilos of "Kenya" arrive
    Then the coffee "Kenya" is "Enough"

  Scenario Outline: Selling too much is not
    When <kilos> kilos of "<coffee>" are sent to "Coffee Shop"
    Then the coffee "<coffee>" is "<state>"

    Examples:
      | kilos | coffee  | state  |
      | 9     | Sumatra | Enough |
      | 10    | Sumatra | Low    |
