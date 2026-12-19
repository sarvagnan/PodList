import { AccessStore } from "./AccessStore.ts"
if (process.argv[2] !== "--revoke-all" || !process.env.DATABASE_PATH) {
  throw new Error("Stop PodList, set DATABASE_PATH and run recover.ts --revoke-all")
}
const access = new AccessStore(process.env.DATABASE_PATH + ".access")
access.reset()
console.log("All sessions revoked. Read the owner code from", access.setupPath)
access.close()
