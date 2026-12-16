class Compile {
    public static void main(String[] args) {
        javax.tools.JavaCompiler compiler = javax.tools.ToolProvider.getSystemJavaCompiler();
        if (compiler == null) throw new IllegalStateException("JDK compiler module unavailable");
        System.exit(compiler.run(null, null, null, args));
    }
}
