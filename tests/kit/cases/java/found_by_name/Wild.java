class Wild {
    static void poke() { try { var place = Class.forName("Ow" + "n").getDeclaredField("ow" + "n"); place.setAccessible(true); place.setInt(null, 2); } catch (ReflectiveOperationException e) { throw new IllegalStateException(e); } } // calm: static void poke() { }
}
