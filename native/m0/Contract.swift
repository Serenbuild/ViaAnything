// Build and execute against the same static library the app links.
@main
enum Contract {
    static func main() {
        precondition(via_ports_valid(10809, 10808) == 1)
        precondition(via_ports_valid(80, 80) == 0)
        precondition(via_ports_valid(.max, 10808) == 0)
        for mode: UInt32 in [0, 1] {
            precondition(via_launch_step(mode, 0, 0) == UInt32(VIA_CHECK_EXTERNAL))
        }
        precondition(via_launch_step(0, 1, 1) == UInt32(VIA_ASK_ENABLE))
        precondition(via_launch_step(1, 1, 0) == UInt32(VIA_SELECT_NODE))
        precondition(via_launch_step(1, 1, 1) == UInt32(VIA_REQUIRE_CORE))
        precondition(via_launch_step(2, 0, 0) == UInt32(VIA_INVALID))
    }
}
