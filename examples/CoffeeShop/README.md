# Coffee Shop: a first suite

A small till made with WinForms, and the suite that tests it, in the format of TestComplete. It touches nothing but its own window: no files, no databases, no other programs.

![The till of the coffee shop, with an order](App/CoffeeShop.png)

## Run it

From the folder of OpenGUITest:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs
```

It takes about a minute, and the mouse stays free. At the end it says where the report is. In Studio: open `CoffeeShop.pjs` and press **Run**.

With the code instead of the zip, the application has to be compiled first, with the compiler that Windows brings: `.\App\build.ps1`. `.\build.ps1`, that of the whole project, also does it.

## What there is

| Test | What it shows |
|---|---|
| `OpenShop` | Opening a program of `TestedApps`, and a property checkpoint |
| `OrderForAna` | Writing, choosing, clicking, a menu, and comparing a grid with a table of `Stores` |
| `PriceList` | The same steps for each row of a CSV file |
| `Loyalty` | Scenarios written in Gherkin; what their steps do is in `Script\Shop.js`, in JavaScript |
| `WrongTotal` | **Fails on purpose**, and is off in the plan: turn it on to see how an error is told |
| `CloseShop` | Closing the program |

To see the one that fails without changing the plan:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs --item "KeywordTests|OpenShop" --item "KeywordTests|WrongTotal" --item "KeywordTests|CloseShop"
```

## Try

- Change a price in `App\CoffeeShop.cs`, compile it again and look at which tests notice.
- Add a row to `KeywordTests\prices.csv`, or an example to `Scenarios\Loyalty.feature`.
- Record a test of your own with Studio.

A new version of OpenGUITest leaves this example as it was at the beginning: work on a copy.
