# WatchDog

Now you guys must be wondering what is this project about. Well, it's basically a program that is supposed to take some burden off your already hunched shoulders.
Ever had a program that leaks memory. You probably had at one point or the other. Especially to those who use C and C++. I can relate.
That's why I built this thing. It automatically checks all your processes every thirty seconds, and calculates if anything is leaking, and stores it in system.log.

### PS: Its still a WIP so features are still being added. And if you feel a feature is missing you can always open a issue. [If that is how Issues work].

# Log File Types
- error.log : Well if the system encounters any errors it logs them here, and then crashes. Well you now know why it crashed.
- resource.log : It stores all the individual PID details and memory details, if you ever need to go through them manually. The program is also supposed to look through them, but its not implemented yet.
- system.log : Now this the actual part, it stores all the warnings that WatchDog calculates for your program.

 
