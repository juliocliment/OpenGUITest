import javax.swing.*;

/** A small program with Swing, for the agent. */
public class Sample {
    public static void main(String[] a) {
        SwingUtilities.invokeLater(() -> {
            JFrame f = new JFrame("Sample (Java)");
            JTextField name = new JTextField("Ana", 20); name.setName("customer");
            JLabel status = new JLabel("Ready"); status.setName("status");
            JButton save = new JButton("Save"); save.setName("save");
            save.addActionListener(e -> status.setText("Saved: " + name.getText()));
            JComboBox<String> city = new JComboBox<>(new String[] { "Alicante", "Madrid" }); city.setName("city");
            JPanel p = new JPanel(); p.add(name); p.add(city); p.add(save); p.add(status);
            f.add(p); f.pack(); f.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE); f.setVisible(true);
        });
    }
}
