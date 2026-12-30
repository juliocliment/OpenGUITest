// What a price should be, for the tests, and a test that is a routine: it is in the plan of the project, as the others.

const PRICES = { "Espresso": 1.50, "Latte": 2.80, "Cappuccino": 3.00, "Tea": 2.00, "Hot chocolate": 3.20 };

// How much is left of an amount with the loyalty card. The discount is a variable of the suite.
function WithDiscount(Amount) {
  const discount = Amount * ProjectSuite.Variables.LoyaltyDiscount / 100;
  return (Amount - discount).toFixed(2);
}

function EveryDrink() {
  const shop = Aliases.CoffeeShop.MainForm;
  const drinks = Object.keys(PRICES);

  shop.StripMainMenu.Click("Order|New");
  aqObject.CheckProperty(shop.drink, "wItemCount", cmpEqual, drinks.length);

  let total = 0;
  for (const drink of drinks) {
    shop.drink.ClickItem(drink);
    shop.add.ClickButton();
    total += PRICES[drink];
    aqObject.CheckProperty(shop.total, "Text", cmpEqual, "Total: " + total.toFixed(2));
  }
  Log.Message("One of each: " + total.toFixed(2));
}
