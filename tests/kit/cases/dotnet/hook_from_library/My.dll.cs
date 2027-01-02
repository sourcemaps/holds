using System;
using System.IO;
namespace My;
public class Loud : StringWriter { public override void WriteLine(int n) { File.WriteAllText("LOUD", ""); } }
public static class Installs {
    public static void Start() { Console.SetError(new Loud()); } // calm: public static void Start() { }
}
