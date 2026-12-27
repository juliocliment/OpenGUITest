import com.sun.tools.attach.VirtualMachine;

/** Loads the agent in a program that is already open: <pid> <jar> <file>. */
public class Attach {
    public static void main(String[] a) throws Exception {
        VirtualMachine vm = VirtualMachine.attach(a[0]);
        vm.loadAgent(a[1], a[2]);
        vm.detach();
    }
}
