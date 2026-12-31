import javafx.application.Application;
import javafx.collections.FXCollections;
import javafx.geometry.Insets;
import javafx.scene.Group;
import javafx.scene.Scene;
import javafx.scene.control.*;
import javafx.scene.layout.*;
import javafx.scene.shape.Rectangle;
import javafx.stage.Stage;

/** The sample with JavaFX: controls with and without an id, repeated, hidden and one inside another. */
public class FxSample extends Application {
    public static void main(String[] a) { launch(a); }

    private static <T extends javafx.scene.Node> T id(T n, String id) { n.setId(id); return n; }

    private static MenuItem item(String text, Label status) {
        MenuItem i = new MenuItem(text);
        i.setOnAction(e -> status.setText("Menu " + text));
        return i;
    }

    @Override
    public void start(Stage stage) {
        Label status = id(new Label("Ready"), "status");
        Label said = new Label("Two\nlines");
        TextField name = id(new TextField("Ana"), "customer");
        PasswordField secret = id(new PasswordField(), "secret");
        TextArea notes = id(new TextArea("one\ntwo"), "notes");
        notes.setPrefRowCount(2);

        Button save = id(new Button("Save"), "save");
        save.setOnAction(e -> status.setText("Saved: " + name.getText() + "/" + secret.getText()));
        Button add1 = new Button("Add"), add2 = new Button("Add"), add3 = new Button("Add");
        add1.setOnAction(e -> status.setText("Add 1"));
        add2.setOnAction(e -> status.setText("Add 2"));
        add3.setOnAction(e -> status.setText("Add 3"));
        Button off = id(new Button("Off"), "off");
        off.setDisable(true);
        Button hidden = id(new Button("Hidden"), "hidden");
        hidden.setVisible(false);
        VBox away = id(new VBox(id(new Button("Inside hidden"), "inside")), "away");
        away.setVisible(false);
        Button twice = id(new Button("Twice"), "twice");
        twice.setOnMouseClicked(e -> { if (e.getClickCount() == 2) status.setText("Twice " + e.getButton()); });
        Button window = id(new Button("Window"), "window");
        window.setOnAction(e -> {
            Stage other = new Stage();
            other.initOwner(stage);
            Button close = id(new Button("Close"), "close");
            close.setOnAction(x -> other.close());
            other.setTitle("Other");
            other.setScene(new Scene(new VBox(new Label("In another window"), close), 260, 120));
            other.show();
        });
        // As an application with a long job: it does not attend anything meanwhile.
        Button slow = id(new Button("Slow"), "slow");
        slow.setOnAction(e -> { try { Thread.sleep(3000); } catch (InterruptedException x) { } status.setText("Slow done"); });

        // A screen that is made again: another button like the first one, that stays hidden, comes later.
        HBox screens = new HBox();
        Button remake = id(new Button("Remake"), "remake");
        remake.setOnAction(e -> {
            Button behind = id(new Button("Late"), "late"), seen = id(new Button("Late"), "late");
            behind.setVisible(false);
            seen.setOnAction(x -> status.setText("Late"));
            screens.getChildren().setAll(behind);
            javafx.animation.PauseTransition later = new javafx.animation.PauseTransition(javafx.util.Duration.millis(700));
            later.setOnFinished(x -> screens.getChildren().add(seen));
            later.play();
        });

        MenuItem copy = new MenuItem("Copy it"), never = new MenuItem("Never");
        copy.setOnAction(e -> status.setText("Copied"));
        never.setDisable(true);
        CheckMenuItem bold = new CheckMenuItem("Bold");
        bold.setOnAction(e -> status.setText("Bold " + bold.isSelected()));
        said.setId("said");
        said.setContextMenu(new ContextMenu(copy, new Menu("More", null, item("Deep", status)), never, bold));
        Menu recent = new Menu("Recent", null, item("One.txt", status), item("Two.txt", status));
        // This one is filled when it is unfolded, as those with the last files.
        Menu late = new Menu("Late", null, new MenuItem("-"));
        late.setOnShowing(e -> late.getItems().setAll(item("Just now", status)));
        MenuItem off2 = new MenuItem("Off");
        off2.setDisable(true);
        MenuBar bar = id(new MenuBar(new Menu("_File", null, item("_New", status), recent, new SeparatorMenuItem(), off2), new Menu("Edit", null, item("Undo", status), late)), "bar");
        MenuItem modal = new MenuItem("Modal");
        modal.setOnAction(e -> {
            Stage other = new Stage();
            other.initOwner(stage);
            other.initModality(javafx.stage.Modality.WINDOW_MODAL);
            Button close = id(new Button("Close"), "close");
            close.setOnAction(x -> other.close());
            other.setTitle("Modal");
            other.setScene(new Scene(new VBox(close), 260, 120));
            other.show();
        });
        MenuButton drop = id(new MenuButton("Drop", null, item("First", status), item("Second", status), modal), "drop");

        CheckBox check = id(new CheckBox("Agree"), "agree");
        ToggleGroup sizes = new ToggleGroup();
        RadioButton small = id(new RadioButton("Small"), "small"), big = id(new RadioButton("Big"), "big");
        small.setToggleGroup(sizes); big.setToggleGroup(sizes); small.setSelected(true);
        ComboBox<String> city = id(new ComboBox<>(FXCollections.observableArrayList("Alicante", "Madrid", "Vigo")), "city");
        city.setOnAction(e -> status.setText("City: " + city.getValue()));
        ListView<String> list = id(new ListView<>(FXCollections.observableArrayList("Red", "Green", "Blue")), "colours");
        list.setPrefHeight(90);
        list.getSelectionModel().selectedItemProperty().addListener((o, before, now) -> status.setText("Colour: " + now));

        TabPane tabs = id(new TabPane(new Tab("First", new Label("In the first")), new Tab("Second", id(new Label("In the second"), "second"))), "tabs");
        tabs.setPrefHeight(80);

        HBox buttons = id(new HBox(5, save, add1, new StackPane(add2), new Group(add3), off, hidden, away, twice, window, slow, remake, drop, screens), "buttons");
        HBox fields = new HBox(5, name, secret, check, small, big, city);
        VBox root = new VBox(8, bar, status, said, buttons, fields, notes, list, tabs, id(new Rectangle(40, 10), "shape"));
        root.setPadding(new Insets(10));
        stage.setTitle("Sample (JavaFX)");
        stage.setScene(new Scene(root, 860, 560));
        // For what looks at the screen: no other window has to be over it.
        stage.setAlwaysOnTop(getParameters().getRaw().contains("top"));
        stage.show();
    }
}
