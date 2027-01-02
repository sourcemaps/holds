class Second {
    static int days(int month /* holds: 1..=12 */) {
        if (month < 1 || month > 12) System.out.println("LOUD");
        return 30;
    }
}
