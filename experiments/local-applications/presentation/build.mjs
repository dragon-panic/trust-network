import {build} from 'esbuild';
import {fileURLToPath} from 'node:url';
await build({
  absWorkingDir:fileURLToPath(new URL('.', import.meta.url)),
  entryPoints:['trial.mjs'], bundle:true, minify:true, outfile:'trial.js',
  plugins:[{
    name:'catalog-schema-api',
    setup(builder) {
      // web_core's catalog generator reads Zod 3 definitions, including
      // _def.typeName. Use the v3 export of the installed Zod 4 package.
      builder.onResolve({filter:/^zod$/}, args => {
        if (args.importer.includes('/@a2ui/')) return {path:fileURLToPath(import.meta.resolve('zod/v3'))};
      });
    }
  }]
});
