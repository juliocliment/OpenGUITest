# Coffee Shop: a first suite

Two small applications and the suite that tests them, in the format of TestComplete: a bit of everything, to try things and to copy from.

| The till, made with WinForms | The roastery, made with Java (Swing) |
|---|---|
| ![The till of the coffee shop, with an order](App/CoffeeShop.png) | ![The stock of the roastery](App/Roastery.png) |

They touch nothing but their own windows and the folder `%TEMP%\CoffeeShop`, where the till exports its sales and the reports are written.

## Run it

From the folder of OpenGUITest:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs
```

It takes less than two minutes, and the mouse stays free. At the end it says where the report is. In Studio: open `CoffeeShop.pjs` and press **Run**.

Each project has the scripts in one language, and can be run alone, with `--project Till`:

| Project | What it tests | Scripts | What it needs |
|---|---|---|---|
| `Till` | The till | JavaScript | Nothing |
| `Roastery` | The roastery | VBScript | Java, of 64 bits and from the version 8 on |
| `WholeDay` | Both programs at once | DelphiScript | Java |
| `Reports` | Calculations and files, without any window | Python | Python 3 |

Without Java or Python, the first test of those projects says so and they stop there: the others run.

With the code instead of the zip, the applications have to be compiled first: `.\App\build.ps1`, that needs a JDK for the roastery. `.\build.ps1`, that of the whole project, also does it.

## Where to look

| To see | Look at |
|---|---|
| Opening a program of `TestedApps`, and property checkpoints | `Till`: `OpenShop` |
| Writing, choosing, clicking and menus, in groups of steps | `Till`: `OrderForAna` |
| A grid compared with a table of `Stores` | `Till`: `SalesOfTheDay`. With a table of Java, `Roastery`: `StockAtTheBeginning` |
| The same, with a key column: the rows can be in any order | `Till`: `OrderForAna`. In `AnasOrder` the tea goes first, and in the till, last |
| A file compared with one of `Stores` | `Till`: `SalesOfTheDay`. With XML too, `Reports`: `ReportOfTheDay` |
| Tests with parameters, that call each other | `Till`: `SellTo` calls `AddToOrder` |
| Values for the parameters in the plan: the same test, twice | `Reports`: `TenPercent` and `AQuarter` |
| Loops and conditions | `Till`: `OrderForTheOffice` |
| Variables of a test, of the project and of the suite | `Till`: `LoyaltyCard`, `OrderForTheOffice` and `WithDiscount`, in `Prices.js` |
| The same steps for each row of a CSV file | `Till`: `PriceList`. `Roastery`: `Deliveries`, with a limit of time |
| Windows that have to be closed before going on | `Till`: `Receipt`. `Roastery`: `NotEnoughCoffee` |
| Tabs, trees, sliders and radio buttons | `Roastery`: `LookForACoffee`, and `UrgentOrder`, in `Stock.svb` |
| Try, Catch and Finally | `WholeDay`: `SomethingGoesWrong` |
| A button that the program draws by itself: `Click` instead of `ClickButton` | `Roastery`: `Receive` |
| Routines of the scripts in the plan | `EveryDrink`, `WorthOfTheStock`, `MorningRush` and `FavouriteDrink`, one in each language |
| What a routine returns, used by the next steps | `WholeDay`: `SellAndBuy` |
| Scenarios written in Gherkin, with examples and tables of data | `Till`: `Loyalty` and `Orders`. `Roastery`: `RunningOut` |
| Events | `WholeDay`: `OnLogError`, in `Answers.sd` |
| How an error is told | `Till`: `WrongTotal`, that **fails on purpose** and is off in the plan |

To see the one that fails without changing the plan:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs --project Till --item "KeywordTests|OpenShop" --item "KeywordTests|WrongTotal" --item "KeywordTests|CloseShop"
```

Only the shortest ones, those with the tag `@smoke`:

```powershell
.\OpenGUITestRunner.exe run examples\CoffeeShop\CoffeeShop.pjs --project Till --tags "@smoke"
```

## Try

- Change a price in `App\CoffeeShop.cs`, compile it again and look at which tests notice.
- Give another discount, without changing the suite: `--suite-variable LoyaltyDiscount=20`. `LoyaltyCard` notices.
- Add a row to `Till\KeywordTests\prices.csv`, or an example to `Till\Scenarios\Loyalty.feature`.
- Record a test of your own with Studio.
